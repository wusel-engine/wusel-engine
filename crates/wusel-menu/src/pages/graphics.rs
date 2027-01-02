// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures of The Settlers IV, in one line: as the game had them, in HD, or in HD and sharp. Several options are
//! behind it. The pictures in HD are the work of others: whoever does not have them is offered them here.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    world::*,
};
use wusel_ui::{
    page::{Entry, Value},
    ui::{Place, Ui},
};

pub(super) const LINE: &str = "graphic-steps";
const HD: &str = "hd_graphics";
/// What the line sets along with it: none of them has a line of its own beside it.
const ALONG: [&str; 2] = ["sharpen", "soft_pictures"];
/// Its steps, as the texts call them.
const STEPS: [&str; 3] = ["graphics-original", "graphics-hd", "graphics-hd-sharp"];
/// Values of `sharpen`: what is in HD as its makers mean it, or more. And those that count as sharp.
const AS_MEANT: i32 = 3;
const SHARP: i32 = 4;
const SHARPS: [i32; 2] = [2, SHARP];

impl Menu {
    fn named_option(&self, key: &str) -> Option<&Opt> {
        self.world.options.iter().find(|o| o.key == key)
    }

    /// Whether this option stands in that line: where all is about Settlers IV, or about all games.
    pub(super) fn is_graphics(&self, o: &Opt) -> bool {
        let here = matches!(self.only_game(), "" | "s4") && self.named_option(HD).is_some_and(|hd| matches!(hd.kind, OptKind::Choice(_)));
        here && (o.key == HD || ALONG.contains(&&*o.key))
    }

    /// The option that stands for the line.
    pub(super) fn graphics_option(&self) -> Option<&Opt> {
        self.named_option(HD)
    }

    pub(super) fn graphics_step(&self, hd: &Opt) -> usize {
        let sharp = self.named_option("sharpen").map_or(0, |o| self.option_value(o));
        match self.option_value(hd) {
            0 => 0,
            _ if hd.lacks.is_some() => 0,
            _ if SHARPS.contains(&sharp) => 2,
            _ => 1,
        }
    }

    pub(super) fn graphics_entry(&self, hd: &Opt) -> Entry {
        let value = Value::Choice { names: STEPS.iter().map(|k| self.t(k).into()).collect(), at: self.graphics_step(hd) };
        let source = hd.lacks.as_ref().and_then(|id| self.world.sources.iter().find(|s| s.id == *id));
        let note = match source {
            Some(s) if s.waits.is_some() || s.busy.is_some() => self.t("graphics-comes"),
            Some(Source { browser: Some(bytes), .. }) => self.tw("graphics-needs", &[("size", &self.gigabytes(*bytes))]),
            _ => String::new(),
        };
        let usual = [Some(hd)].into_iter().chain(ALONG.map(|k| self.named_option(k))).flatten();
        let base = self.world.presets.get(self.world.preset).map_or(2, |p| p.base.min(2));
        let changed = usual.into_iter().any(|o| o.presets.is_some_and(|p| p[base] != self.option_value(o)));
        Entry { changed, off: hd.off.is_some(), note: note.into(), ..Entry::new(self.id(LINE), &self.t("graphics"), &self.t("graphics-help"), value) }
    }

    pub(super) fn choose_graphics(&mut self, ui: &mut Ui, step: usize) {
        let Some(hd) = self.named_option(HD) else { return };
        // (as the game had them, and yet sharper or softer: so an older version may have left it)
        let more = || self.option_value(hd) > 0 || ALONG.iter().any(|k| self.named_option(k).is_some_and(|o| self.option_value(o) > 0));
        if hd.off.is_some() || step == self.graphics_step(hd) && (step > 0 || !more()) {
            return;
        }
        match hd.lacks.clone() {
            Some(source) if step > 0 => self.ask_for_graphics(ui, &source, step),
            _ => self.set_graphics(ui, step),
        }
    }

    /// Every option behind this step.
    pub(crate) fn set_graphics(&mut self, ui: &mut Ui, step: usize) {
        let Some(hd) = self.named_option(HD) else { return };
        let now = self.option_value(hd);
        let best = if let OptKind::Choice(all) = &hd.kind { all.len() as i32 - 1 } else { 1 };
        // (whoever has chosen small pictures for a small computer, or another ground, keeps them)
        let set = match step {
            0 => vec![(HD, 0), ("hd_ground", 0), ("sharpen", 0), ("soft_pictures", 0)],
            _ => {
                let ground = (now == 0).then_some(("hd_ground", 1));
                let sharp = if step == 1 { AS_MEANT } else { SHARP };
                [(HD, if now == 0 { best } else { now }), ("sharpen", sharp), ("soft_pictures", 1)].into_iter().chain(ground).collect()
            }
        };
        for (key, value) in set {
            if self.named_option(key).is_some_and(|o| self.option_value(o) != value) {
                self.set_option(ui, key, value);
            }
        }
    }

    /// The pictures in HD are not here: whose they are, how large, and whether to load them now.
    fn ask_for_graphics(&mut self, ui: &mut Ui, source: &str, step: usize) {
        let Some(s) = self.world.sources.iter().find(|s| s.id == source) else { return };
        let Some(bytes) = s.browser.filter(|_| s.waits.is_none() && s.busy.is_none()) else { return self.show_source(ui, source) };
        let size = self.tw("settle-finer-size", &[("size", &self.in_gigabytes(bytes))]);
        let text = [self.t("settle-finer-long"), self.t("settle-finer-who"), size].join("\n\n");
        let q = Question { text, ..self.question("settle-finer-ask", "", &["settle-finer-no", "settle-finer-yes"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Graphics(source.into(), step)));
    }

    /// Yes: the browser loads them, and from then on the game has them.
    pub(crate) fn load_graphics(&mut self, ui: &mut Ui, source: String, step: usize) {
        self.set_graphics(ui, step);
        self.out(Out::Browser(source));
    }
}
