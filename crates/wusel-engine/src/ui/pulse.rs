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

/// How far to the right a line may go that ends at this height, beside a map so many times as
/// large as the original's.
fn edge(bottom: f32, times: f32) -> f32 {
    91.0 * times - bottom / 2.0
}

impl Ui {
    pub(super) fn draw_pulse(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, batch: &mut Batch) {
        if self.pulse_hidden {
            return;
        }
        let times = self.map_times();
        let mut y = TOP * times;
        for line in self.pulse.clone() {
            let mut fits = |f: &u8| LEFT + self.text.line_width(&line, *f) <= edge(y + TextRenderer::line_height(*f), times);
            let font = LETTERS.into_iter().find(|f| fits(f)).unwrap_or(LETTERS[1]);
            let r = [LEFT, y, edge(y, times) - LEFT, TextRenderer::line_height(font)];
            self.text.draw(device, queue, &mut cache.atlas, batch, &line, font, r, Align::Left, true, false);
            y += r[3];
        }
    }
}
