// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The frame of a window, the border of the screen and hints.

use crate::{
    first,
    geom::{Rect, rect},
    look::{Font, Part, Pic},
    paint::{Align, Painter, YELLOW, ink},
};

/// Height of a window that is folded: title and lower edge.
pub const FOLDED: i32 = 31;

/// Parts of a frame the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Close,
    Fold,
    Pin,
    Title,
}

#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub at: Rect,
    pub active: bool,
    pub folded: bool,
    pub pinned: bool,
    /// Windows that have to be answered cannot be folded.
    pub modal: bool,
    /// There is no button to close it: the original's question whether to end the game.
    pub answer: bool,
    /// Whether the button for it is there: when it can be reached or shows
    /// that the window is pinned.
    pub can_pin: bool,
    /// What the pointer is on, and whether it is pressed or drags.
    pub over: Option<Handle>,
    pub down: bool,
    /// That of the first game: it has no title and no buttons.
    pub first: bool,
}

impl Frame {
    /// With its real height.
    pub fn area(&self) -> Rect {
        rect(self.at.x, self.at.y, self.at.w, if self.folded { FOLDED } else { self.at.h })
    }

    fn button(&self, h: Handle) -> Rect {
        let a = self.at;
        match h {
            Handle::Close => rect(a.x, a.y, 16, 16),
            Handle::Fold => rect(a.right() - 16, a.y, 16, 16),
            Handle::Pin => rect(a.right() - 34, a.y, 16, 16),
            Handle::Title => rect(a.x + 16, a.y, a.w - 32, 20),
        }
    }

    pub fn handle(&self, x: i32, y: i32) -> Option<Handle> {
        if self.first {
            return None;
        }
        let mut all = Vec::new();
        if !self.answer {
            all.push(Handle::Close);
        }
        if !self.modal {
            all.push(Handle::Fold);
            if self.can_pin {
                all.push(Handle::Pin);
            }
        }
        all.push(Handle::Title);
        all.into_iter().find(|h| self.button(*h).contains(x, y))
    }

    pub fn draw(&self, p: &mut Painter, title: &str, background: Pic) {
        let a = self.area();
        if self.first {
            return first::frame(p, a, background);
        }
        // One black pixel all around keeps it apart from the world.
        p.fill(a, [0, 0, 0, 255]);
        let a = a.inset(1);
        let part = Pic::Part;
        let size = |p: &Painter, x: Part| p.look.size(part(x));
        if !self.folded {
            // The texture begins at the window's corner, below the frame.
            p.clip(rect(a.x + 10, a.y + 20, a.w - 20, a.h - 31));
            p.tiled(background, rect(a.x - 1, a.y - 1, a.w - 9, a.h - 10), 0, false, [255; 4]);
            p.unclip();
        }
        let (left, right) = (size(p, Part::CornerLeft), size(p, Part::CornerRight));
        p.pic(part(Part::CornerLeft), a.x, a.y);
        p.pic(part(Part::CornerRight), a.right() - right.w, a.y);
        let bar = match (self.active, self.down && self.over == Some(Handle::Title)) {
            (_, true) => Part::TitleHeld,
            (true, _) => Part::TitleActive,
            _ => Part::Title,
        };
        p.tiled(part(bar), rect(a.x + left.w, a.y, a.w - left.w - right.w, 20), 0, false, [255; 4]);
        let look = |h: Handle, normal: Part, over: Part, down: Part| match (self.over == Some(h), self.down) {
            (true, true) => down,
            (true, false) => over,
            _ => normal,
        };
        if !self.answer {
            let b = self.button(Handle::Close);
            p.pic(part(look(Handle::Close, Part::Close, Part::CloseOver, Part::CloseDown)), b.x + 1, b.y + 1);
        }
        // Long titles may reach over the corners, up to the buttons.
        let (from, mut to) = (a.x + 18, a.right() - 18);
        if !self.modal {
            let b = self.button(Handle::Fold);
            p.pic(part(look(Handle::Fold, Part::Fold, Part::FoldOver, Part::FoldDown)), b.x - 1, b.y + 1);
            if self.can_pin {
                let b = self.button(Handle::Pin);
                let normal = if self.pinned { Part::PinDown } else { Part::Pin };
                p.pic(part(look(Handle::Pin, normal, Part::PinOver, Part::PinDown)), b.x, b.y);
                to = b.x - 2;
            }
        }
        let fits = p.look.width(Font::Medium, title) <= to - from;
        let font = if fits { Font::Medium } else { Font::Small };
        let text = p.look.shorten(font, title, to - from);
        let half = p.look.width(font, &text) / 2;
        let x = (a.x + a.w / 2).min(to - half).max(from + half);
        let y = a.y + (22 - p.look.height(font)) / 2;
        p.text(font, &text, x, y, Align::Center, ink(YELLOW));
        let knob = size(p, Part::Knob);
        if !self.folded {
            let h = a.h - 20 - knob.h;
            p.tiled(part(Part::Left), rect(a.x, a.y + 20, 10, h), 0, false, [255; 4]);
            p.tiled(part(Part::Right), rect(a.right() - 10, a.y + 20, 10, h), 0, false, [255; 4]);
        }
        p.clip(rect(a.x + knob.w, a.bottom() - 10, a.w - 2 * knob.w, 10));
        p.tiled(part(Part::Bottom), rect(a.x, a.bottom() - 11, a.w, 11), 0, false, [255; 4]);
        p.unclip();
        p.pic(part(Part::Knob), a.x, a.bottom() - knob.h);
        p.pic(part(Part::Knob), a.right() - knob.w, a.bottom() - knob.h);
    }
}

/// The stone border around the whole screen.
pub fn border(p: &mut Painter, w: i32, h: i32) {
    let part = Pic::Part;
    let (top, side) = (p.look.size(part(Part::ScreenTop)), p.look.size(part(Part::ScreenSide)));
    let all = [255; 4];
    p.tiled(part(Part::ScreenTop), rect(0, 0, w, top.h), 0, false, all);
    p.tiled(part(Part::ScreenTop), rect(0, h - top.h, w, top.h), 0, false, all);
    p.tiled(part(Part::ScreenSide), rect(0, 0, side.w, h), 0, false, all);
    p.tiled(part(Part::ScreenSide), rect(w - side.w, 0, side.w, h), 0, false, all);
    for (corner, right, low) in [
        (Part::ScreenTopLeft, false, false),
        (Part::ScreenTopRight, true, false),
        (Part::ScreenBottomLeft, false, true),
        (Part::ScreenBottomRight, true, true),
    ] {
        let s = p.look.size(part(corner));
        p.pic(part(corner), if right { w - s.w } else { 0 }, if low { h - s.h } else { 0 });
    }
}

/// A hint for what is chosen with keys, on the lower edge of `window`: there
/// it covers nothing.
pub fn key_hint(p: &mut Painter, text: &str, window: Rect, view: Rect) {
    let w = p.look.width(Font::Medium, text) + 6;
    if w > view.w {
        return hint(p, text, window, view);
    }
    let (x, h) = (window.center().0, p.look.height(Font::Medium) + 2);
    let at = rect(x - w / 2, window.bottom() - 11, w, h).kept_in(view);
    p.shade(at, 0xD0);
    p.text(Font::Medium, text, at.x + w / 2, at.y + 1, Align::Center, ink(YELLOW));
}

/// A hint beside `near`, inside `view`.
pub fn hint(p: &mut Painter, text: &str, near: Rect, view: Rect) {
    let lines = p.look.wrap(Font::Medium, text, 260.min(view.w - 12));
    let line = p.look.height(Font::Medium) + 2;
    let w = lines.iter().map(|l| p.look.width(Font::Medium, l)).max().unwrap_or(0) + 4;
    let h = lines.len() as i32 * line + 2;
    let mut at = rect(near.right() + 5, near.y, w, h);
    if at.right() > view.right() {
        at.x = near.x - 5 - w;
    }
    if at.x < view.x {
        // No room beside it: below or above.
        at.x = near.x;
        at.y = if near.bottom() + 4 + h <= view.bottom() { near.bottom() + 4 } else { near.y - 4 - h };
    }
    let at = at.kept_in(view);
    p.shade(at, 0x9F);
    for (i, l) in lines.iter().enumerate() {
        p.text(Font::Medium, l, at.x + 2, at.y + 2 + i as i32 * line, Align::Left, ink(YELLOW));
    }
}
