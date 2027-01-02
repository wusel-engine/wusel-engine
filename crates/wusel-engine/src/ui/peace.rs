//! How long the peace lasts that people have agreed on before the match ([`Peace`]): a sign at the top
//! of the land as large as the numbers in the corner (`pulse.rs`), and for a while the word that it is over. Above
//! it stands, as long as it is so, that the player has cheats, and in a match for a best list the time and what the
//! own army is worth.

use super::Ui;
use super::flat::{ALL, CHEATS, Letters, Sides, coat};
use super::pulse::{HIGH, SIZE, widest};
use crate::objects::SpriteCache;
use crate::sprite::Batch;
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

const LETTERS: Letters = (SIZE, true);

impl Ui {
    /// How far down this sign reaches.
    pub(crate) fn peace_reaches(&self) -> f32 {
        HIGH * (u8::from(self.script.peace.is_some()) + u8::from(self.script.cheats) + u8::from(self.script.might.is_some())) as f32
    }

    /// At the very top that the player has cheats, in red, below it the army for a best list and then the peace, yellow in its last minutes. And
    /// where the box around both is.
    pub(super) fn top_sign(&mut self) -> Option<(Vec<(String, [u8; 3])>, [f32; 4])> {
        let cheats = self.script.cheats.then(|| (tr!("cheats-on"), CHEATS));
        let might = self.script.might.map(|(s, might)| (tr!("might-sign", time = super::script::hms(s).as_str(), might = might), coat().ink));
        let peace = self.script.peace.map(|p| (text(p), if p.warns() { coat().notice } else { coat().ink }));
        let all: Vec<_> = cheats.into_iter().chain(might).chain(peace).collect();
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
    }
}
