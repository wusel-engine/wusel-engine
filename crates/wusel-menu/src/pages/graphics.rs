// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures of The Settlers IV, in one line: as the game had them, in HD, or in HD and sharp. Several options are
//! behind it. The pictures in HD are the work of others: whoever does not have them is asked here, in the same words as
//! where the games are set up, and the program loads them.

use super::bought::percent;
use crate::{menu::Menu, world::*};
use wusel_ui::{
    page::{Entry, Value},
    ui::Ui,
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
        match self.option_value(hd) {
            _ if self.graphics_come() => self.graphics_then(),
            0 => 0,
            _ if hd.lacks.is_some() => 0,
            _ => self.graphics_then(),
        }
    }

    /// The step that it is with the pictures in HD.
    pub(super) fn graphics_then(&self) -> usize {
        let sharp = self.named_option("sharpen").map_or(0, |o| self.option_value(o));
        if SHARPS.contains(&sharp) { 2 } else { 1 }
    }

    /// The program is loading them.
    fn graphics_come(&self) -> bool {
        matches!(self.world.getting.finer, Some(Fetch::Coming(_)))
    }

    pub(super) fn graphics_entry(&self, hd: &Opt) -> Entry {
        let value = Value::Choice { names: STEPS.iter().map(|k| self.t(k).into()).collect(), at: self.graphics_step(hd) };
        let source = hd.lacks.as_ref().and_then(|id| self.world.sources.iter().find(|s| s.id == *id));
        let note = match source {
            Some(_) if let Some(Fetch::Coming(part)) = &self.world.getting.finer => self.tw("settle-loads", &[("part", &percent(*part))]),
            Some(s) if s.waits.is_some() || s.busy.is_some() => self.t("graphics-comes"),
            Some(_) if let Some(Fetch::Failed(_)) = &self.world.getting.finer => self.t("finer-failed"),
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
            Some(source) if step > 0 && !self.graphics_come() => self.ask_for_graphics(ui, &source, step),
            _ => {
                self.set_graphics(ui, step);
                // (this is how one does without them after all)
                if step == 0 && self.graphics_come() {
                    self.finer_answered(ui, false);
                }
            }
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

    /// The pictures in HD are not here: the same question as where the games are set up.
    fn ask_for_graphics(&mut self, ui: &mut Ui, source: &str, step: usize) {
        // (the player's browser may be loading them already)
        let elsewhere = self.world.sources.iter().any(|s| s.id == source && (s.waits.is_some() || s.busy.is_some()));
        match self.world.getting.finer {
            Some(Fetch::Away | Fetch::Failed(_)) if !elsewhere => self.ask_finer(ui, Some(step)),
            _ => self.show_source(ui, source),
        }
    }
}
