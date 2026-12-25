//! The sign while a match runs some minutes ahead: how many are left, on the ground of the side
//! panel, in the middle at the top.

use super::Ui;
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use crate::text::Align;

const HIGH: f32 = 28.0;
/// The line at the bottom that grows with the minute.
const LINE: f32 = 3.0;

impl Ui {
    pub(super) fn draw_ahead(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) {
        let Some((minutes, part)) = self.script.ahead else { return };
        let text = tr!("minutes-ahead", n = minutes);
        let w = (self.text.line_width(&text, 6) + 40.0).round();
        // (below the sign of the peace)
        let y = self.peace_sign().map_or(0.0, |(.., r)| r[1] + r[3] + 2.0);
        let x = (210.0 + (self.screen.0 as f32 - 210.0 - w) / 2.0).max(210.0).round();
        self.draw_button(gpu, cache, sets, batch, white, [x, y, w, HIGH], false, false);
        self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, &text, 6, [x, y, w, HIGH - LINE], Align::Center, true, false);
        let long = w - 12.0;
        batch.push_rect(white, [x + 6.0, y + HIGH - LINE - 3.0, long, LINE], [0, 0, 0, 120]);
        batch.push_rect(white, [x + 6.0, y + HIGH - LINE - 3.0, (long * part).round(), LINE], [230, 210, 160, 255]);
    }
}
