//! The numbers at the small map (`crate::pulse`): on the stone beside its lower left corner.

use super::Ui;
use crate::objects::SpriteCache;
use crate::sprite::Batch;
use crate::text::{Align, TextRenderer};

/// Letters from the largest that may be to the smallest.
const LETTERS: [u8; 2] = [11, 12];
/// The stone ends at the slanted edge of the map, which goes one to the left with each two down.
pub(super) const TOP: f32 = 82.0;
const LEFT: f32 = 4.0;

/// How far to the right a line may go that ends at this height.
fn edge(bottom: f32) -> f32 {
    91.0 - bottom / 2.0
}

impl Ui {
    pub(super) fn draw_pulse(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, batch: &mut Batch) {
        if self.pulse_hidden {
            return;
        }
        let mut y = TOP;
        for line in self.pulse.clone() {
            let mut fits = |f: &u8| LEFT + self.text.line_width(&line, *f) <= edge(y + TextRenderer::line_height(*f));
            let font = LETTERS.into_iter().find(|f| fits(f)).unwrap_or(LETTERS[1]);
            let r = [LEFT, y, edge(y) - LEFT, TextRenderer::line_height(font)];
            self.text.draw(device, queue, &mut cache.atlas, batch, &line, font, r, Align::Left, true, false);
            y += r[3];
        }
    }
}
