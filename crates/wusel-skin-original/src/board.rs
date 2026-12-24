// SPDX-License-Identifier: GPL-3.0-or-later

//! What the looks of all games need: pieces by name, and a page on which
//! everything has its place.

use crate::art::{self, Cut};
use wusel_input::draw::Image;
use wusel_ui::{node::*, page::*, screen::Room, theme::{Role, Theme}};

/// Pictures by name, each made larger once.
#[derive(Default)]
pub struct Pieces(Vec<(String, Image)>);

impl Pieces {
    pub fn add(&mut self, name: &str, i: Image) {
        self.0.push((name.into(), i));
    }

    /// Something with two ends: so many pixels of it are the first and the last.
    pub fn add_in_three(&mut self, name: &str, i: &Image, (first, last): (u32, u32)) {
        let part = |x: u32, w: u32| art::crop(i, Cut(x as i32, 0, w, i.h));
        self.add(&format!("{name}-first"), part(0, first));
        self.add(&format!("{name}-mid"), part(first, i.w - first - last));
        self.add(&format!("{name}-last"), part(i.w - last, last));
    }

    /// They are enlarged on a few processors: somebody waits.
    pub fn done(self) -> Vec<(String, Image)> {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let all = &self.0;
        let some = || {
            let mut out = Vec::new();
            while let Some((name, i)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                out.push((name.clone(), art::twice(i)));
            }
            out
        };
        std::thread::scope(|s| {
            let others: Vec<_> = (0..3).map(|_| s.spawn(some)).collect();
            let mut out = some();
            out.extend(others.into_iter().filter_map(|t| t.join().ok()).flatten());
            out
        })
    }
}

/// A page: ornaments lie below, what can be read or pressed above them. All places are in units
/// from the upper left corner of the area nothing cuts off.
pub struct Stage {
    pub w: f32,
    pub h: f32,
    kids: Vec<Node>,
}

impl Stage {
    pub fn new(room: &Room) -> Stage {
        Stage { w: room.w, h: room.h, kids: Vec::new() }
    }

    /// It may stick out, and go on behind the camera of a phone.
    pub fn ornament(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        self.kids.push(n.width(Len::Units(w)).height(Len::Units(h)).hangs((0.0, 0.0), (0.0, 0.0), (x, y)));
    }

    pub fn piece(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32) {
        self.ornament(picture(id(name), w, h), x, y, w, h);
    }

    /// It stays where everybody can see and reach it.
    pub fn put(&mut self, n: Node, x: f32, y: f32, w: f32, h: f32) {
        let part = |at: f32, size: f32, all: f32| if all - size > 0.5 { (at / (all - size)).clamp(0.0, 1.0) } else { 0.0 };
        let (w, h) = (w.min(self.w), h.min(self.h));
        let (ax, ay) = (part(x, w, self.w), part(y, h, self.h));
        self.kids.push(n.width(Len::Units(w)).height(Len::Units(h)).anchor(ax, ay));
    }

    pub fn done(self) -> Node {
        stack(self.kids).fill()
    }
}

/// About as wide as this is in letters of that kind.
pub fn wide(s: &str, role: Role, theme: &Theme) -> f32 {
    let size = theme.texts[role as usize].size;
    s.chars().map(|c| if c as u32 > 0x2e80 { 1.02 } else if c.is_uppercase() { 0.72 } else { 0.56 }).sum::<f32>() * size
}

/// The first thing that can be done on a page: its own button.
pub fn main_act(page: &Page) -> Option<&Item> {
    match page.part("act")? {
        Body::Items(l) => l.items.first(),
        _ => None,
    }
}

/// What an item is besides its looks.
pub fn acts(i: &Item, mut n: Node) -> Node {
    (n.key, n.hold, n.first, n.off) = (i.key, i.hold, i.first, i.locked);
    n.help(if i.help.is_empty() { &i.note } else { &i.help })
}

/// Pages that are about nothing one chooses from.
pub fn is_quiet(page: &Page) -> bool {
    !page.parts.iter().any(|p| ["list", "main", "people"].contains(&p.slot))
}

/// Sheets lie over a page, and some pages over a land.
pub fn has_a_ground(page: &Page) -> bool {
    !matches!(&*page.kind, "choose" | "seat" | "message" | "behind" | "land" | "choosing")
}
