//! How long the peace lasts that people have agreed on before the match ([`Peace`]): a sign at the top
//! of the land as large as the numbers in the corner (`pulse.rs`), and for a while the word that it is over. Above
//! it stands, as long as it is so, that the player has cheats.

use super::Ui;
use super::flat::{ALL, CHEATS, Letters, Sides, coat};
use super::pulse::{HIGH, SIZE, widest};
use crate::objects::SpriteCache;
use crate::sprite::Batch;
use wusel_match::agreed::Peace;

pub(crate) fn text(peace: Peace) -> String {
    let time = |s: u32| if s < 3600 { format!("{}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) };
    match peace {
        Peace::Left(s) => tr!("peace-left", time = time(s).as_str()),
        Peace::Over => tr!("peace-over"),
        Peace::Arms(s) => tr!("peace-arms", time = time(s).as_str()),
    }
}

const LETTERS: Letters = (SIZE, true);
/// The last seconds: a large number below the sign.
const COUNT: Letters = (64.0, true);
const COUNT_BOX: [f32; 2] = [120.0, 88.0];

impl Ui {
    /// How far down this sign reaches.
    pub(crate) fn peace_reaches(&self) -> f32 {
        HIGH * (u8::from(self.script.peace.is_some()) + u8::from(self.script.cheats)) as f32
    }

    /// At the very top that the player has cheats, in red, and below it the peace, yellow in its last minutes. And
    /// where the box around both is.
    pub(super) fn top_sign(&mut self) -> Option<(Vec<(String, [u8; 3])>, [f32; 4])> {
        let cheats = self.script.cheats.then(|| (tr!("cheats-on"), CHEATS));
        let peace = self.script.peace.map(|p| (text(p), if p.warns() { coat().notice } else { coat().ink }));
        let all: Vec<_> = cheats.into_iter().chain(peace).collect();
        // (as wide as with the widest numbers of that length: it stands still)
        let wide = all.iter().map(|(text, _)| self.text.wide(&widest(text), LETTERS.0, LETTERS.1)).fold(0.0, f32::max);
        let w = (wide + 28.0).round();
        // in the middle of the land, right of the panel
        let x = (210.0 + (self.screen.0 as f32 - 210.0 - w) / 2.0).max(210.0).round();
        (!all.is_empty()).then(|| (all, [x, 0.0, w, self.peace_reaches()]))
    }

    pub(super) fn draw_peace(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch) {
        let Some((all, at)) = self.top_sign() else { return };
        self.draw_sign(gpu, cache, batch, at, Sides { top: false, ..ALL });
        for (n, (text, colour)) in all.iter().enumerate() {
            self.say_amid(gpu, cache, batch, text, LETTERS, *colour, [at[0], HIGH * n as f32, at[2], HIGH]);
        }
        if let Some(s) = self.script.peace.and_then(Peace::counts) {
            let [w, h] = COUNT_BOX;
            let place = [(at[0] + (at[2] - w) / 2.0).round(), at[3] + 24.0, w, h];
            self.draw_sign(gpu, cache, batch, place, ALL);
            self.say_amid(gpu, cache, batch, &s.to_string(), COUNT, coat().notice, place);
        }
    }
}
