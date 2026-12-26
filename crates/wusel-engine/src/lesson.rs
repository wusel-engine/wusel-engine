//! What the script of a map learns from this screen: what is in the view and what is chosen, if it
//! asks, and what was pressed and opened, in the original's lessons. All of it goes into the match
//! as orders of the player (`wusel_game::screen`), so that it is the same on every machine, in
//! replays and in savegames.

use crate::scene::Scene;
use crate::ui::Context;
use wusel_game::game::Command;
use wusel_game::grid::Pos;
use wusel_game::screen::{News, Question};

/// The buttons of a lesson's window: go on, and say it again.
pub(crate) const NEXT: u16 = 1712;
pub(crate) const AGAIN: u16 = 1711;

/// How wide the panel is.
const PANEL: f32 = 210.0;
/// So many ticks after an answer it is given again, if it did not arrive.
const PATIENCE: u32 = 50;

/// An answer, and the tick it was given.
pub(crate) struct Said {
    what: Question,
    yes: bool,
    at: u32,
}

impl Scene {
    /// Somebody plays here, and now.
    fn speaks(&self) -> bool {
        self.player != 0 && self.looked.is_none() && !self.session.is_replay() && !self.session.is_back()
    }

    /// Something was pressed or opened: the lessons wait for it.
    pub(crate) fn tell_script(&mut self, news: News) {
        if self.flow.info.tutorial.is_some() && self.speaks() {
            self.session.command(self.player, Command::Screen { player: self.player, news });
        }
    }

    /// After every step: what the script wants to know, if the answer is another one now.
    pub(crate) fn answer_script(&mut self) {
        for news in std::mem::take(&mut self.ui.script.news) {
            self.tell_script(news);
        }
        let g = self.game();
        if g.script.asked.is_empty() || !self.speaks() {
            return;
        }
        let (tick, me) = (g.tick, self.player);
        let mut chosen = self.mil.selected.clone();
        if let Context::Building { id } = self.ui.context {
            chosen.push(id);
        }
        let answers: Vec<(Question, bool, bool)> = g
            .script
            .asked
            .iter()
            .map(|a| {
                let yes = if let Question::Seen(p) = a.what { self.sees(p) } else { g.is_chosen(a.what, &chosen) };
                (a.what, yes, a.yes.contains(&me))
            })
            .collect();
        for (what, yes, known) in answers {
            let waits = |s: &Said| s.what == what && s.yes == yes && tick.saturating_sub(s.at) < PATIENCE;
            if yes == known || self.flow.said.iter().any(waits) {
                continue;
            }
            self.flow.said.retain(|s| s.what != what);
            self.flow.said.push(Said { what, yes, at: tick });
            self.session.command(me, Command::Screen { player: me, news: News::Answer { to: what, yes } });
        }
    }

    /// Is this place in the view, beside the panel?
    fn sees(&self, p: Pos) -> bool {
        let w = &self.game().world;
        if !w.inside(p) {
            return false;
        }
        let at = crate::landscape::point_pos(p.x as u32, p.y as u32, w.height[w.idx(p)]);
        let (width, height) = self.view_size();
        let cam = &self.camera;
        let x = (at[0] - cam.center[0]) * cam.zoom + width as f32 / 2.0;
        let y = (at[1] - cam.center[1]) * cam.zoom + height as f32 / 2.0;
        (PANEL..width as f32).contains(&x) && (0.0..height as f32).contains(&y)
    }
}
