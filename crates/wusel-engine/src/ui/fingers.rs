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

/// The lowest part of the panel has the ground, in every tribe's pictures; that much of it is within
/// and with its rim.
const PANEL: usize = 1;
const PART: [f32; 4] = [6.0, 3.0, 193.0, 159.0];
const ROMANS: u32 = 9;
/// The rim with its shadow.
const RIM: f32 = 6.0;

/// The gold of the rims, for what we have to draw ourselves.
pub(super) const GOLD: Metal = Metal { light: [255, 247, 170], middle: [231, 170, 40], dark: [122, 74, 16], edge: [16, 10, 4] };

/// What is on a button.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Face {
    /// A picture of the panel.
    Whole(u16),
    /// This part of one.
    Part(u16, [f32; 4]),
    /// A part of one that only the Romans have.
    Roman(u16, [f32; 4]),
    Own,
}

fn face(symbol: Symbol) -> Face {
    match symbol {
        // (it has a 60 for the seconds)
        Symbol::Minute => Face::Whole(296),
        Symbol::Zoom => Face::Roman(975, [2.0, 3.0, 26.0, 23.0]),
        // (beside the building that people are sent away from)
        Symbol::Hand => Face::Part(105, [0.0, 0.0, 16.0, 24.0]),
        Symbol::Box => Face::Whole(183),
        Symbol::Signals => Face::Part(203, [4.0, 0.0, 50.0, 30.0]),
        Symbol::Look => Face::Own,
        // (its list of messages is where one writes: the button is only for other games)
        Symbol::Chat | Symbol::Draw => Face::Own,
        Symbol::Attack => Face::Part(205, [6.0, 0.0, 45.0, 30.0]),
        Symbol::Help => Face::Whole(338),
    }
}

/// What is below it.
fn note(symbol: Symbol) -> &'static str {
    if symbol == Symbol::Minute { "" } else { symbol.note() }
}

/// How much larger a picture of the size `w` x `h` can be: in quarters, and at least so that it fits.
fn enlarged(w: f32, h: f32, room: [f32; 2]) -> f32 {
    let most = (room[0] / w.max(1.0)).min(room[1] / h.max(1.0));
    if most >= 1.0 { ((most * 4.0).floor() / 4.0).min(3.0) } else { most }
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
        let ground = self.container(PANEL).map(|c| c.background);
        let ground = ground.zip(sets.get(self.set)).and_then(|(n, gfx)| self.image(device, queue, cache, gfx, n, 0));
        // (what is on it belongs to the panels: see [`super::told`])
        if let (Some(s), Some(at)) = (&ground, self.help_at.filter(|_| crate::options::four_has_help())) {
            plate(batch, s, at.map(|v| v as f32), [255; 4]);
        }
        for b in std::mem::take(&mut self.fingers) {
            let at = b.at.map(|v| v as f32);
            let shade = if b.held { [150, 150, 150, 255] } else { [255; 4] };
            if let Some(s) = &ground {
                plate(batch, s, at, shade);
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
            let name = b.name.clone();
            let [wide, _] = self.name_size(&name);
            self.draw_name((device, queue), cache, batch, &name, [x.min(screen - wide).max(0.0).round(), y + h + 6.0]);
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
        let (set, image, cut) = match face(b.symbol) {
            Face::Whole(image) => (self.set, Some(image), None),
            Face::Part(image, cut) => (self.set, Some(image), Some(cut)),
            Face::Roman(image, cut) => (ROMANS, Some(image), Some(cut)),
            Face::Own => (self.set, None, None),
        };
        let image = image.zip(sets.get(set)).and_then(|(n, gfx)| self.image(device, queue, cache, gfx, n, 0));
        let s = image.unwrap_or_else(|| own(cache, &mut self.finger_pictures));
        let part = cut.filter(|_| image.is_some()).unwrap_or([0.0, 0.0, s.size[0], s.size[1]]);
        let part = [part[0] + s.offset[0], part[1] + s.offset[1], part[2], part[3]];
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
        assert!(Symbol::ALL.into_iter().filter(|s| face(*s) == Face::Own).eq([Symbol::Look, Symbol::Chat, Symbol::Draw]));
    }

    /// Every tribe's pictures have the ground with its rim, and what is on the buttons (with the
    /// installed game only).
    #[test]
    fn all_tribes_have_the_pictures() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut sets = Sets::new(&dir.join("Gfx"));
        for tribe in [0, 1, 2, 3, 4] {
            let ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            let gfx = sets.get(ui.set).unwrap();
            let ground = gfx.image(ui.container(PANEL).unwrap().background.into()).unwrap();
            let is_gold = |[x, y]: [f32; 2]| {
                let at = (y as usize * ground.width as usize + x as usize) * 4;
                ground.rgba[at] > 160 && ground.rgba[at + 1] > 90 && ground.rgba[at + 2] < 80
            };
            // (the rim begins and ends with the part)
            let [left, top, wide, high] = PART;
            let ends = [[left, 80.0, 1.0, 0.0], [left + wide - 1.0, 80.0, -1.0, 0.0], [100.0, top, 0.0, 1.0], [100.0, top + high - 1.0, 0.0, -1.0]];
            for [x, y, dx, dy] in ends {
                assert!((0..3).map(|n| n as f32).any(|n| is_gold([x + dx * n, y + dy * n])), "tribe {tribe}: {x},{y}");
                assert!(!is_gold([x + dx * RIM, y + dy * RIM]), "tribe {tribe}: {x},{y}");
            }
            for symbol in Symbol::ALL {
                let (set, image, cut) = match face(symbol) {
                    Face::Whole(n) => (ui.set, n, [0.0; 4]),
                    Face::Part(n, cut) => (ui.set, n, cut),
                    Face::Roman(n, cut) => (ROMANS, n, cut),
                    Face::Own => continue,
                };
                let image = sets.get(set).unwrap().image(image.into()).unwrap();
                assert!((20..=60).contains(&image.width) && (18..=64).contains(&image.height), "tribe {tribe}: {symbol:?} {}x{}", image.width, image.height);
                assert!(cut[0] + cut[2] <= image.width as f32 && cut[1] + cut[3] <= image.height as f32, "tribe {tribe}: {symbol:?}");
            }
        }
    }
}
