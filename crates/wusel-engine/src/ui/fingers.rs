// SPDX-License-Identifier: GPL-3.0-or-later

//! The buttons for fingers over the land ([`crate::fingers`]), as if the game had always had them:
//! the mossy stone and the golden rim of its panel, and on it the pictures of its own buttons.

use super::Ui;
use crate::fingers::{Button, Key, Symbol};
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use crate::text::{Align, TextRenderer};
use wusel_players::fingers::{Metal, drawing};

/// So wide they are at least: the game's own pictures and the rim.
pub const LEAST: f32 = 40.0;

/// The ground of the lowest part of the panel, and the part of it within and with its rim.
const GROUND: u16 = 587;
const PART: [f32; 4] = [6.0, 3.0, 193.0, 159.0];
/// The rim with its shadow.
const RIM: f32 = 6.0;

/// The gold of the rims, for what we have to draw ourselves.
const GOLD: Metal = Metal { light: [255, 247, 170], middle: [231, 170, 40], dark: [122, 74, 16], edge: [16, 10, 4] };

/// What is on a button.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Face {
    /// A picture of the panel.
    Whole(u16),
    /// So much of it from the left.
    Left(u16, f32),
    Own,
}

fn face(symbol: Symbol) -> Face {
    match symbol {
        // (it has a 60 for the seconds)
        Symbol::Minute => Face::Whole(296),
        Symbol::Zoom => Face::Whole(975),
        // (beside the building that people are sent away from)
        Symbol::Hand => Face::Left(105, 16.0),
        Symbol::Box => Face::Whole(183),
        Symbol::Signals => Face::Whole(203),
        Symbol::Look => Face::Own,
        Symbol::Attack => Face::Whole(205),
        Symbol::Help => Face::Whole(338),
    }
}

/// What is below it.
fn note(symbol: Symbol) -> &'static str {
    if symbol == Symbol::Minute { "" } else { symbol.note() }
}

/// A picture of the size `w` x `h` as large as there is room, in halves; the smallest it can be is
/// what just fits.
fn enlarged(w: f32, h: f32, room: [f32; 2]) -> f32 {
    let most = (room[0] / w.max(1.0)).min(room[1] / h.max(1.0));
    if most >= 1.0 { ((most * 2.0).floor() / 2.0).min(3.0) } else { most }
}

impl Ui {
    /// Where the row at the upper right is, if there is one.
    pub(super) fn finger_row(&self) -> Option<[f32; 4]> {
        let mut row = self.fingers.iter().filter(|b| matches!(b.key, Key::Minute | Key::Zoom | Key::Drag)).map(|b| b.at.map(|v| v as f32));
        let first = row.next()?;
        let right = row.map(|b| b[0] + b[2]).fold(first[0] + first[2], f32::max);
        Some([first[0], first[1], right - first[0], first[3]])
    }

    /// Below the interface.
    pub fn draw_fingers(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch) {
        let white = self.white(device, queue, cache);
        for b in std::mem::take(&mut self.fingers) {
            let at = b.at.map(|v| v as f32);
            let shade = if b.held { [150, 150, 150, 255] } else { [255; 4] };
            let ground = sets.get(self.set).and_then(|gfx| self.image(device, queue, cache, gfx, GROUND, 0));
            if let Some(s) = ground {
                plate(batch, &s, at, shade);
            }
            if b.lit {
                let [x, y, w, h] = at;
                batch.push_rect(&white, [x + RIM, y + RIM, w - 2.0 * RIM, h - 2.0 * RIM], [255, 214, 90, 90]);
            }
            self.draw_face(device, queue, cache, sets, batch, &b);
            self.fingers.push(b);
        }
        if let Some(b) = self.fingers.iter().find(|b| b.held) {
            let ([x, y, _, h], screen) = (b.at.map(|v| v as f32), self.screen.0 as f32);
            crate::label::draw(device, queue, &mut cache.atlas, &mut self.text, batch, &white, &b.name, (x, y + h - 12.0), screen, 1.0);
        }
    }

    fn draw_face(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, b: &Button) {
        const FONT: u8 = 9;
        let ([x, y, w, h], by) = (b.at.map(|v| v as f32), if b.held { 1.0 } else { 0.0 });
        let (x, y, note) = (x + by, y + by, note(b.symbol));
        let line = if note.is_empty() { 0.0 } else { TextRenderer::line_height(FONT) - 2.0 };
        let room = [w - 2.0 * RIM - 2.0, h - 2.0 * RIM - 2.0 - line];
        let middle = [x + w / 2.0, y + (h - line) / 2.0];
        let tint = if b.held { [200, 200, 200, 255] } else { [255; 4] };
        let own = |cache: &mut SpriteCache, made: &mut Vec<(Symbol, u32, SpriteRef)>| {
            let side = (room[0].min(room[1]) * 0.8).round().max(8.0) as u32;
            if let Some(m) = made.iter().find(|m| (m.0, m.1) == (b.symbol, side)) {
                return m.2;
            }
            let s = cache.atlas.add(device, queue, side, side, &drawing(b.symbol, side, &GOLD), [0.0; 2]);
            made.push((b.symbol, side, s));
            s
        };
        let (image, wide) = match face(b.symbol) {
            Face::Whole(image) => (Some(image), None),
            Face::Left(image, wide) => (Some(image), Some(wide)),
            Face::Own => (None, None),
        };
        let image = image.and_then(|n| sets.get(self.set).and_then(|gfx| self.image(device, queue, cache, gfx, n, 0)));
        let s = image.unwrap_or_else(|| own(cache, &mut self.finger_pictures));
        let part = [s.offset[0], s.offset[1], wide.filter(|_| image.is_some()).unwrap_or(s.size[0]).min(s.size[0]), s.size[1]];
        let k = if image.is_some() { enlarged(part[2], part[3], room) } else { 1.0 };
        let (wide, high) = (part[2] * k, part[3] * k);
        batch.push_part(&s, part, [(middle[0] - wide / 2.0).round(), (middle[1] - high / 2.0).round(), wide, high], tint);
        if !note.is_empty() {
            let r = [x, y + h - RIM - line - 1.0, w, line];
            self.text.draw(device, queue, &mut cache.atlas, batch, note, FONT, r, Align::Center, true, false);
        }
    }
}

/// The ground with its rim around it in any size: the corners as they are, the sides and the middle
/// from as much of it as is needed.
fn plate(batch: &mut Batch, s: &SpriteRef, [x, y, w, h]: [f32; 4], tint: [u8; 4]) {
    for [to, long, from] in pieces(w, PART[2]) {
        for [below, high, top] in pieces(h, PART[3]) {
            batch.push_part(s, [PART[0] + from, PART[1] + top, long, high], [x + to, y + below, long, high], tint);
        }
    }
}

/// How a length is put together from one of `have`: to where, how long, from where.
fn pieces(len: f32, have: f32) -> Vec<[f32; 3]> {
    let end = RIM.min(len / 2.0);
    let mut all = vec![[0.0, end, 0.0], [len - end, end, have - end]];
    let mut at = end;
    while at < len - end {
        let long = (have - 2.0 * end).min(len - end - at);
        all.push([at, long, end]);
        at += long;
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plate_has_no_gaps() {
        for len in [40.0, 79.0, 193.0, 400.0] {
            let mut all = pieces(len, 193.0);
            all.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let mut at = 0.0;
            for [to, long, from] in all {
                assert_eq!(to, at, "{len}");
                assert!(from >= 0.0 && from + long <= 193.0, "{len}");
                at += long;
            }
            assert_eq!(at, len);
        }
    }

    /// Nothing is drawn beyond the button.
    #[test]
    fn pictures_fit() {
        for (w, h) in [(28.0, 62.0), (24.0, 21.0), (40.0, 30.0)] {
            for side in [LEAST, 60.0, 79.0, 140.0] {
                let room = side - 2.0 * RIM - 2.0;
                let k = enlarged(w, h, [room, room]);
                assert!(w * k <= room && h * k <= room && k <= 3.0, "{w}x{h} in {side}: {k}");
            }
        }
        assert!(Symbol::ALL.into_iter().filter(|s| face(*s) == Face::Own).eq([Symbol::Look]));
    }
}
