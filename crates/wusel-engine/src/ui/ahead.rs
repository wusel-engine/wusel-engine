//! The sign while a match runs some minutes ahead: how many are left, in the middle at the top.

use super::Ui;
use super::flat::{ALL, OVER_LAND, coat};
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
        self.say_amid(gpu, cache, batch, &text, OVER_LAND, coat().ink, [x, y, w, HIGH - 2.0 * LINE]);
        let (long, deep) = (w - 28.0, coat().deep);
        batch.push_rect(white, [x + 14.0, y + HIGH - LINE - 6.0, long, LINE], [deep[0], deep[1], deep[2], 0xff]);
        batch.push_rect(white, [x + 14.0, y + HIGH - LINE - 6.0, (long * part).round(), LINE], coat().level);
    }
}
