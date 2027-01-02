// SPDX-License-Identifier: GPL-3.0-or-later

//! What lies over a match of Settlers IV in the one look for that ([`crate::flat`]), also with the interface of the
//! original: signs that stay there, and labels.

use super::Ui;
pub(super) use crate::flat::{ALL, CHEATS, Coat, Sides};
use crate::objects::SpriteCache;
use crate::sprite::Batch;
use crate::text::TextRenderer;
use wusel_match::GameId;

/// Letters: how high their line is, and whether they are bold.
pub(super) type Letters = (f32, bool);
/// The name in a label, and what is said about it.
pub(super) const TITLE: Letters = (19.0, true);
pub(super) const TEXT: Letters = (18.0, false);
/// Something for everybody, and how high its lines are.
const NOTE: Letters = (25.0, true);
const NOTE_LINE: f32 = 30.0;
/// What stands over the land as long as it is so, and how high its lines are.
pub(super) const OVER_LAND: Letters = (20.0, false);
pub(super) const OVER_LAND_LINE: f32 = 23.0;
/// From one line to the next.
pub(super) const LINE: f32 = 20.0;
/// What is free in a label: at the sides, and above and below.
pub(super) const PAD: [f32; 2] = [12.0, 8.0];

/// The colours of all of it: those of our menus, or with the interface of the original the same as in other games.
pub(super) fn coat() -> &'static Coat {
    crate::flat::of(Some(GameId::S4))
}

impl Ui {
    /// The ground of a sign that is always there.
    pub(super) fn draw_sign(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, at: [f32; 4], sides: Sides) {
        self.boxes.draw(gpu, &mut cache.atlas, batch, coat().sign, at, sides);
    }

    /// The ground of a label that comes and goes.
    pub(super) fn draw_label(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, at: [f32; 4]) {
        self.boxes.draw(gpu, &mut cache.atlas, batch, coat().tip, at, ALL);
    }

    /// A button with a word or a picture on it.
    pub(super) fn draw_flat(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, at: [f32; 4], on: bool, hover: bool) {
        let look = if on { coat().chosen } else if hover { coat().over } else { coat().button };
        self.boxes.draw(gpu, &mut cache.atlas, batch, look, at, ALL);
    }

    /// A word in the middle of a place, smaller where it does not fit.
    pub(super) fn say_amid(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, words: &str, letters: Letters, colour: [u8; 3], [x, y, w, h]: [f32; 4]) {
        let wide = self.text.wide(words, letters.0, letters.1);
        let letters = if wide > w { ((letters.0 * w / wide).floor().max(8.0), letters.1) } else { letters };
        let left = x + ((w - self.text.wide(words, letters.0, letters.1)) / 2.0).round();
        self.say(gpu, cache, batch, words, letters, colour, [left, y, h]);
    }

    /// Something for everybody in the middle of the land (the panel stays free), so far down: the match pauses, somebody is missing.
    pub(crate) fn draw_notice(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, words: &str, top: f32) {
        let screen = self.screen.0 as f32;
        let left = self.panel_end().min(screen / 2.0);
        let all = lines(&mut self.text, words, (screen - left - 60.0).max(100.0), NOTE);
        let wide = all.iter().map(|l| self.text.wide(l, NOTE.0, NOTE.1)).fold(0.0, f32::max) + 48.0;
        let high = all.len() as f32 * NOTE_LINE + 12.0;
        let at = [(left + (screen - left - wide) / 2.0).round(), top.round(), wide, high];
        self.draw_sign(gpu, cache, batch, at, ALL);
        for (n, line) in all.iter().enumerate() {
            self.say_amid(gpu, cache, batch, line, NOTE, coat().ink, [at[0], at[1] + 6.0 + n as f32 * NOTE_LINE, wide, NOTE_LINE]);
        }
    }

    /// One line in the middle of the height of a place, from its left side on.
    pub(super) fn say(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, words: &str, (px, bold): Letters, colour: [u8; 3], [x, y, h]: [f32; 3]) {
        self.text.write(gpu.0, gpu.1, &mut cache.atlas, batch, words, px, bold, colour, [x, y + ((h - px) / 2.0).round()]);
    }

    /// How large a label with only a name is.
    pub(crate) fn name_size(&mut self, name: &str) -> [f32; 2] {
        [self.text.wide(name, TITLE.0, TITLE.1) + 2.0 * PAD[0], LINE + PAD[1]]
    }

    /// A label with only a name; `at`: its upper left corner.
    pub(crate) fn draw_name(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, name: &str, [x, y]: [f32; 2]) {
        let [w, h] = self.name_size(name);
        self.draw_label(gpu, cache, batch, [x, y, w, h]);
        self.say(gpu, cache, batch, name, TITLE, coat().name, [x + PAD[0], y, h]);
    }
}

/// Words in lines that are at most so wide.
pub(super) fn lines(text: &mut TextRenderer, words: &str, wide: f32, (px, bold): Letters) -> Vec<String> {
    crate::painter::wrap(words, wide, |s| text.wide(s, px, bold))
}
