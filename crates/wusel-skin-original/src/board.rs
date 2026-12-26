// SPDX-License-Identifier: GPL-3.0-or-later

//! What the looks of all games need: pieces by name, and a page on which
//! everything has its place.

use crate::art::{self, Cut};
use wusel_input::{action::Action, draw::Image};
use wusel_menu::{behind, usual};
pub use wusel_menu::usual::front::{SWITCH_BELOW, Stage, Start, acts, wide};
use wusel_ui::{geom::Dir, node::*, page::*, screen::Room, theme::{Plate, Role, Theme}};

/// Pictures by name, each made larger once.
#[derive(Default)]
pub struct Pieces {
    small: Vec<(String, Image)>,
    /// These are large enough.
    large: Vec<(String, Image)>,
    /// So is everything that comes.
    fine: bool,
}

impl Pieces {
    /// `fine`: what is added has two pixels for each one of the game already.
    pub fn new(fine: bool) -> Pieces {
        Pieces { fine, ..Pieces::default() }
    }

    pub fn add(&mut self, name: &str, i: Image) {
        let to = if self.fine { &mut self.large } else { &mut self.small };
        to.push((name.into(), i));
    }

    /// Something whose middle is repeated between its edges: left, top, right, below.
    pub fn add_frame(&mut self, name: &str, i: Image, edges: (u32, u32, u32, u32)) {
        self.large.push((name.into(), art::twice_framed(&i, edges)));
    }

    /// Made for screens of today: it stays as it is.
    pub fn add_large(&mut self, name: &str, i: Image) {
        self.large.push((name.into(), i));
    }

    /// Something with two ends: so many pixels of the game's are the first and the last.
    pub fn add_in_three(&mut self, name: &str, i: &Image, (first, last): (u32, u32)) {
        let k = if self.fine { 2 } else { 1 };
        let (first, last) = (first * k, last * k);
        let part = |x: u32, w: u32| art::crop(i, Cut(x as i32, 0, w, i.h));
        self.add(&format!("{name}-first"), part(0, first));
        self.add(&format!("{name}-mid"), part(first, i.w - first - last));
        self.add(&format!("{name}-last"), part(i.w - last, last));
    }

    /// They are enlarged on a few processors: somebody waits.
    pub fn done(self) -> Vec<(String, Image)> {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let all = &self.small;
        let some = || {
            let mut out = Vec::new();
            while let Some((name, i)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                out.push((name.clone(), art::twice(i)));
            }
            out
        };
        std::thread::scope(|s| {
            let others: Vec<_> = (0..3).map(|_| s.spawn(some)).collect();
            let mut out = self.large;
            out.extend(some());
            out.extend(others.into_iter().filter_map(|t| t.join().ok()).flatten());
            out
        })
    }
}

/// A page of the original on a screen: places are its pixels from the upper left.
pub struct Ground {
    pub stage: Stage,
    /// Units per pixel of the original.
    pub z: f32,
    /// How large the screen is in those pixels.
    pub w: f32,
    pub h: f32,
    /// Where it begins, in units.
    pub x: f32,
    pub y: f32,
    /// A screen on which every line counts.
    pub low: bool,
}

impl Ground {
    /// 600 pixels high. `cut`: so many of them above and below may leave a low screen.
    pub fn new(room: &Room, cut: (f32, f32)) -> Ground {
        Ground::of((560.0, 600.0), room, cut)
    }

    /// The page is so high, and needs so much of its width.
    pub fn of((broad, high): (f32, f32), room: &Room, cut: (f32, f32)) -> Ground {
        let low = room.h < 820.0;
        let cut = if low { cut } else { (0.0, 0.0) };
        // (upright the page is stretched: it has to be wide enough for words)
        let z = (room.screen.h / (high - cut.0 - cut.1)).min(room.screen.w / broad);
        let h = (room.screen.h / z + cut.0 + cut.1).max(high);
        Ground { stage: Stage::new(room), z, w: room.screen.w / z, h, x: room.screen.x, y: room.screen.y - cut.0 * z, low }
    }

    pub fn piece(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) {
        self.ornament(picture(id(name), 1.0, 1.0), x, y, w, h);
    }

    /// One of the pieces that may be stretched.
    pub fn stretched(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) {
        self.ornament(space().look(name), x, y, w, h);
    }

    /// The same side by side, so wide each.
    pub fn repeated(&mut self, name: &str, (from, to): (f32, f32), wide: f32, y: f32, h: f32) {
        let mut x = from;
        while x < to {
            self.stretched(name, x, y, wide + 1.0, h);
            x += wide;
        }
    }

    pub fn ornament(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        let z = self.z;
        self.stage.ornament(n, self.x + x * z, self.y + y * z, w * z, h * z);
    }

    pub fn put(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        let z = self.z;
        self.stage.put(n, self.x + x * z, self.y + y * z, w * z, h * z);
    }

    /// Something with two ends, so wide; `small`: of its size in the original.
    #[allow(clippy::too_many_arguments)]
    pub fn in_three(&mut self, name: &str, (first, last): (u32, u32), x: f32, y: f32, w: f32, h: f32, small: f32) {
        let (a, c) = (first as f32 * small, last as f32 * small);
        // (the middle lies a little under both ends)
        self.stretched(&format!("{name}-mid"), x + a - 0.4, y, w - a - c + 0.8, h);
        self.piece(&format!("{name}-first"), x, y, a, h);
        self.piece(&format!("{name}-last"), x + w - c, y, c, h);
    }
}

/// A button for this word: with room for the picture of its key. `letters`: how much wider those
/// of the game are.
pub fn button_width(s: &str, letters: f32, theme: &Theme) -> f32 {
    wide(s, Role::Label, theme) * letters + 130.0
}

/// The first thing that can be done on a page: its own button.
pub fn main_act(page: &Page) -> Option<&Item> {
    match page.part("act")? {
        Body::Items(l) => l.items.first(),
        _ => None,
    }
}

/// What stands at the foot of a page, from left to right: the way back, the button for what has
/// no room on the page, and the first thing that can be done.
pub struct Foot<'a> {
    pub page: &'a Page,
    pub left: f32,
    pub right: f32,
    pub y: f32,
    pub high: f32,
    /// Buttons for words: at least so wide, and how much wider the letters of the game are.
    pub least: f32,
    pub letters: f32,
    /// The way back does not look like other buttons.
    pub back: Option<&'static str>,
}

impl Foot<'_> {
    /// `most`: no more than this part of the foot.
    fn wide(&self, word: &str, most: f32, theme: &Theme) -> f32 {
        button_width(word, self.letters, theme).clamp(self.least, ((self.right - self.left) * most).max(self.least))
    }

    /// Puts it there. The answer: everything else of the page, as large as `room`.
    pub fn with(self, stage: &mut Stage, room: &Room, theme: &Theme) -> Node {
        const GAP: f32 = 14.0;
        const MORE: f32 = 96.0;
        let act = main_act(self.page);
        let back = self.page.back.as_ref().map(|word| (word, self.wide(word, 0.35, theme)));
        let from = self.left + back.map_or(0.0, |b| b.1 + GAP);
        let ready = |i: &Item| matches!(i.sign, Some(Sign::Ready | Sign::Unready));
        let act_wide = |i: &Item| self.wide(&i.name, 0.6, theme) + if ready(i) { 44.0 } else { 0.0 };
        let to = self.right - act.map_or(0.0, |i| act_wide(i) + GAP);
        let (what, more) = if to - from >= MORE { usual::inside_apart(self.page, room, theme) } else { (usual::inside(self.page, room, theme, None), None) };
        // a stick leads from each to the next, however far that is
        let button = |i: Id, name: &str| press(i, row(vec![label(name).lines(1).centered().wide()]));
        let between = more.as_ref().map(|_| behind("*"));
        if let Some((word, w)) = back {
            let n = button(BACK, word).key(Action::Back);
            let mut n = if let Some(look) = self.back { n.look(look) } else { n.plate(Plate::Button) };
            if let Some(next) = between.or(act.map(|i| i.id)) {
                n = n.way(Dir::Right, next);
            }
            stage.put(n, self.left, self.y, w, self.high);
        }
        if let Some(mut n) = more {
            if back.is_some() {
                n = n.way(Dir::Left, BACK);
            }
            if let Some(i) = act {
                n = n.way(Dir::Right, i.id);
            }
            stage.put(n, from, self.y, MORE, self.high);
        }
        if let Some(i) = act {
            // (whether somebody is ready is a field that is green or red)
            let what = match i.sign {
                Some(s) if ready(i) => press(i.id, row(vec![sign(s, 34.0), label(&i.name).lines(1).centered().wide()])),
                _ => button(i.id, &i.name),
            };
            let mut n = acts(i, what.plate(Plate::Main));
            if let Some(last) = between.or(back.map(|_| BACK)) {
                n = n.way(Dir::Left, last);
            }
            let w = act_wide(i);
            stage.put(n, self.right - w, self.y, w, self.high);
        }
        what
    }
}

/// Pages that are about nothing one chooses from.
pub fn is_quiet(page: &Page) -> bool {
    !page.parts.iter().any(|p| ["list", "main", "people"].contains(&p.slot))
}

/// The room of a page whose help has the lower edge for itself ([`Page::told`]): what frames the page
/// ends above that.
pub fn above_the_help(page: &Page, room: &Room) -> Room {
    let mut r = *room;
    if page.told.is_some() {
        r.screen.h = r.screen.h.min(r.h - r.screen.y);
    }
    r
}

/// Sheets lie over a page, and some pages over a land.
pub fn has_a_ground(page: &Page) -> bool {
    !matches!(&*page.kind, "choose" | "seat" | "message" | "behind" | "land" | "choosing")
}
