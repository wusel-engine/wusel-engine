// SPDX-License-Identifier: GPL-3.0-or-later

//! What the platform around the client has to do with the pages: its
//! questions, savegames of the player's elsewhere, rooms it opens or joins.

use super::{Home, gather};
use crate::menu::{Question, QuestionKey};
use crate::platform::{RemoteSave, ToAccount};
use crate::settings;
use std::sync::mpsc::channel;
use wusel_menu::world::Net;

impl Home {
    pub(crate) fn failure(&self) -> Option<String> {
        match &self.menu.world.lobby.state {
            Net::Failed(why) if !self.rooms.busy() && self.rooms.room.is_none() => Some(why.clone()),
            _ => None,
        }
    }

    /// The room that was hosted again begins.
    pub(crate) fn start_now(&mut self) {
        if let Some(news) = self.rooms.start_again() {
            self.news(news);
        }
    }

    // ---- questions ----

    pub(crate) fn question(&self) -> Option<&Question> {
        self.question.as_ref()
    }

    pub(crate) fn ask(&mut self, question: Option<Question>) {
        if let Some(old) = self.question.take() {
            self.menu.unask(&mut self.ui, old.id);
        }
        self.question = question;
        self.ask_again();
    }

    pub(crate) fn take_answer(&mut self, id: &str) -> Option<u8> {
        self.answer.take_if(|a| a.0 == id).map(|a| a.1)
    }

    /// A question stays until there is an answer, also on the next page; but
    /// it does not take the place of a message somebody still reads.
    pub(super) fn ask_again(&mut self) {
        let Some(q) = &self.question else { return };
        if self.menu.asking().is_some() || ["loading", "welcome"].contains(&self.menu.page()) {
            return;
        }
        let answers = in_order(q).map(|c| c.label.clone()).collect();
        let q = wusel_menu::Question { id: q.id.into(), title: q.title.clone(), text: q.text.clone(), answers, input: None };
        self.menu.ask(&mut self.ui, q);
    }

    /// An answer from the pages.
    pub(super) fn answered(&mut self, id: &str, answer: usize) {
        if id == super::release::BY_HAND {
            return self.release_starts();
        }
        if id == super::installing::GONE {
            return self.acts.push(super::Act::Quit);
        }
        if let Some(q) = self.question.take_if(|q| q.id == id) {
            self.answer = in_order(&q).nth(answer).map(|c| (q.id, c.answer));
        }
    }

    // ---- accounts ----

    /// Somebody else plays, or gets an account of their own.
    pub(super) fn account(&mut self, to: ToAccount) {
        self.close_room();
        if !matches!(to, ToAccount::Number(_)) {
            self.loading(tr!("menu-loading"), None, false);
        }
        let (tx, rx) = channel();
        let work = move || _ = tx.send(crate::platform::get().use_account(to).map_err(|e| format!("{e:#}")));
        match std::thread::Builder::new().name("account".into()).spawn(work) {
            Ok(_) => self.signing = Some(rx),
            Err(e) => self.error(&e.to_string()),
        }
    }

    pub(super) fn look_account(&mut self) {
        let Some(done) = self.signing.as_ref().and_then(|r| r.try_recv().ok()) else { return };
        self.signing = None;
        self.loaded();
        // everything that is the player's is another one's now
        let w = &mut self.menu.world;
        (w.options, w.numbers, w.progress) = (gather::options(), gather::numbers(w.language), super::progress());
        gather::presets(w);
        w.campaign_preset = settings::get().campaign_preset.min(2).into();
        w.online.account = gather::account();
        if let Some(p) = w.people.iter_mut().find(|p| p.seat == 0) {
            p.name = crate::platform::get().player_name();
        }
        self.remote_saves.clear();
        w.replays = gather::replays();
        self.saves_changed();
        self.speak();
        if let Err(why) = done {
            self.error(&why);
        }
    }

    // ---- savegames ----

    pub(crate) fn set_remote_saves(&mut self, saves: Vec<RemoteSave>) {
        if saves != self.remote_saves {
            self.remote_saves = saves;
            self.saves_changed();
        }
    }

    pub(super) fn saves_changed(&mut self) {
        let w = &mut self.menu.world;
        w.saves = gather::saves(&self.remote_saves);
        gather::previews(w);
        w.last = gather::last(&w.saves);
        self.menu.refresh(&mut self.ui);
    }

    /// Something to know, for a moment.
    pub(super) fn notify(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        match self.desk() {
            Some(desk) => desk.message(text),
            None => self.ui.notify(text, 5.0),
        }
    }
}

/// The harmless answer first, as the pages want it, and the one for "Enter"
/// last.
fn in_order(q: &Question) -> impl Iterator<Item = &crate::menu::Choice> {
    let rank = |c: &&crate::menu::Choice| match c.key {
        QuestionKey::Esc => 0,
        QuestionKey::Enter => 2,
        _ => 1,
    };
    let mut all: Vec<_> = q.choices.iter().collect();
    all.sort_by_key(rank);
    all.into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Choice;
    use wusel_menu::world::Save;

    #[test]
    fn going_back_is_the_harmless_answer() {
        let choice = |answer, key| Choice { answer, label: answer.to_string(), key, button: None };
        let choices = vec![choice(1, QuestionKey::Enter), choice(2, QuestionKey::Char('K')), choice(3, QuestionKey::Esc)];
        let q = Question { id: "sync", title: String::new(), text: String::new(), choices };
        assert_eq!(in_order(&q).map(|c| c.answer).collect::<Vec<_>>(), [3, 2, 1]);
    }

    #[test]
    fn continue_means_a_savegame_that_is_here() {
        let save = |id: &str, elsewhere| Save { id: id.into(), elsewhere, ..Save::default() };
        assert_eq!(gather::last(&[save("a", true), save("b", false)]).and_then(|l| l.save).as_deref(), Some("b"));
        assert_eq!(gather::last(&[save("a", true)]), None);
    }
}
