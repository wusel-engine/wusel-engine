//! How long the peace lasts that people have agreed on before the match ([`Peace`]): a small
//! sign at the top of the land, and for a while the word that it is over.

use super::Ui;
use crate::objects::SpriteCache;
use crate::sprite::{Batch, SpriteRef};
use crate::text::Align;
use wusel_match::agreed::Peace;

pub(crate) fn text(peace: Peace) -> String {
    match peace {
        Peace::Left(s) => {
            let time = if s < 3600 { format!("{}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) };
            tr!("peace-left", time = time.as_str())
        }
        Peace::Over => tr!("peace-over"),
    }
}

impl Ui {
    pub(super) fn draw_peace(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, batch: &mut Batch, white: &SpriteRef) {
        let Some(peace) = self.script.peace else { return };
        let (text, font) = (text(peace), if peace.warns() { 13 } else { 6 });
        let w = (self.text.width(device, queue, &mut cache.atlas, &text, font) + 24.0).round();
        // in the middle of the land, right of the panel
        let x = (210.0 + (self.screen.0 as f32 - 210.0 - w) / 2.0).max(210.0).round();
        let r = [x, 0.0, w, 22.0];
        batch.push_rect(white, r, [0, 0, 0, 144]);
        self.text.draw(device, queue, &mut cache.atlas, batch, &text, font, r, Align::Center, true, false);
    }
}
