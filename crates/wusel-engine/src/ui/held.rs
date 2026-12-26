// SPDX-License-Identifier: GPL-3.0-or-later

//! Whoever holds Ctrl, Shift or Alt for a moment sees what can be done with it (the option
//! `held_help`): a small box in the lower right corner, above the messages.

use super::Ui;
use super::explain::note_edge;
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use crate::text::{Align, TextRenderer};
use wusel_input::key::Mods;

/// The letters of what is held, and of the lines below it.
const TITLE: u8 = 9;
const TEXT: u8 = 6;
/// Between what is pressed and what it does, and below the title.
const GAP: f32 = 14.0;
const BELOW: f32 = 4.0;
/// Between the box and the edges of the view.
const EDGE: f32 = 6.0;

pub struct BesideHeld {
    pub mods: Mods,
    pub title: String,
    /// What is pressed as well, and what it does then.
    pub rows: Vec<[String; 2]>,
}

/// Where the box has its corner: at the right, above `bottom`, and never outside of the view.
fn corner([w, h]: [f32; 2], right: f32, bottom: f32) -> [f32; 2] {
    [(right - w - EDGE).max(0.0).round(), (bottom - h - EDGE).max(0.0).round()]
}

impl Ui {
    pub(super) fn draw_beside_held(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) {
        // (the explanation of a button may have the same corner)
        if self.tip.is_some() || self.beside_held.as_ref().is_none_or(|b| b.rows.is_empty()) {
            return;
        }
        let Some(b) = self.beside_held.take() else { return };
        let mut widest = |i: usize| b.rows.iter().map(|r| self.text.line_width(&r[i], TEXT)).fold(0.0, f32::max).ceil();
        let (keys, words) = (widest(0), widest(1));
        let wide = (keys + GAP + words).max(self.text.line_width(&b.title, TITLE).ceil());
        let (first, line) = (TextRenderer::line_height(TITLE) + BELOW, TextRenderer::line_height(TEXT));
        let [left, above, right] = note_edge();
        let size = [left + wide + right, first + line * b.rows.len() as f32 + 2.0 * above];
        let screen = [self.screen.0 as f32, self.screen.1 as f32];
        let bottom = self.messages_top_at(screen[0] - size[0] - EDGE).unwrap_or(screen[1]);
        let [x, y] = corner(size, screen[0], bottom);
        self.draw_note((device, queue), cache, sets, batch, white, [x, y, size[0], size[1]]);
        let (x, mut y) = (x + left, y + above);
        self.text.draw(device, queue, &mut cache.atlas, batch, &b.title, TITLE, [x, y, wide, first], Align::Left, false, false);
        y += first;
        for [key, does] in &b.rows {
            self.text.draw(device, queue, &mut cache.atlas, batch, key, TEXT, [x, y, keys, line], Align::Left, false, false);
            self.text.draw(device, queue, &mut cache.atlas, batch, does, TEXT, [x + keys + GAP, y, words, line], Align::Left, false, false);
            y += line;
        }
        self.beside_held = Some(b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stays_in_the_view() {
        assert_eq!(corner([200.0, 100.0], 1280.0, 720.0), [1074.0, 614.0]);
        assert_eq!(corner([200.0, 100.0], 1280.0, 600.0), [1074.0, 494.0], "above the messages");
        assert_eq!(corner([700.0, 500.0], 640.0, 480.0), [0.0, 0.0]);
    }
}
