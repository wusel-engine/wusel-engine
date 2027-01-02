//! The sign while a match runs some minutes ahead: how many are left, in the middle at the top.

use super::Ui;
use super::flat::{ALL, INK, NOTICE, OVER_LAND};
use crate::objects::SpriteCache;
use crate::sprite::{Batch, SpriteRef};

const HIGH: f32 = 37.0;
/// The line at the bottom that grows with the minute.
const LINE: f32 = 3.0;

impl Ui {
    pub(super) fn draw_ahead(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, white: &SpriteRef) {
        let Some((minutes, part)) = self.script.ahead else { return };
        let text = tr!("minutes-ahead", n = minutes);
        let w = (self.text.wide(&text, OVER_LAND.0, OVER_LAND.1) + 40.0).round();
        // (below the sign of the peace)
        let y = self.top_sign().map_or(0.0, |(_, r)| r[1] + r[3] + 4.0);
        let x = (210.0 + (self.screen.0 as f32 - 210.0 - w) / 2.0).max(210.0).round();
        self.draw_sign(gpu, cache, batch, [x, y, w, HIGH], ALL);
        self.say_amid(gpu, cache, batch, &text, OVER_LAND, INK, [x, y, w, HIGH - 2.0 * LINE]);
        let long = w - 28.0;
        batch.push_rect(white, [x + 14.0, y + HIGH - LINE - 6.0, long, LINE], [0x0b, 0x0e, 0x09, 0xff]);
        batch.push_rect(white, [x + 14.0, y + HIGH - LINE - 6.0, (long * part).round(), LINE], [NOTICE[0], NOTICE[1], NOTICE[2], 255]);
    }
}
