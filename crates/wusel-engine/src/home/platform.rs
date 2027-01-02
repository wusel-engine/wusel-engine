// SPDX-License-Identifier: GPL-3.0-or-later

//! What the platform around the client has to do with the pages: its
//! questions, savegames of the player's elsewhere, rooms it opens or joins.

use super::{Home, gather};
use crate::menu::{Question, QuestionKey};
use crate::platform::{RemoteSave, ToAccount};
use crate::{edition, paths, savegame, settings};
use anyhow::Context;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, SystemTime};
use wusel_menu::world::Net;

/// The code with which another machine gets this account. (The code itself is only on the page.)
#[derive(Default)]
pub(super) enum Code {
    #[default]
    None,
    Comes(Receiver<Result<(String, Duration), String>>),
    /// Good until then; so many seconds are shown.
    Until(SystemTime, u32),
}

/// A copy of all savegames for the player's downloads. What to say about it.
pub(super) fn zip_saves() -> anyhow::Result<String> {
    let folder = super::sources::downloads().with_context(|| tr!("saves-no-downloads"))?;
    let day = crate::dates::day_at(crate::replay::unix_now());
    let zip = edition::free_zip(&folder, &format!("{} savegames {day}", wusel_setup::FOLDER));
    if !edition::pack_saves(&paths::saves_dir(), &zip)? {
        return Ok(tr!("saves-zip-none"));
    }
    Ok(tr!("saves-zipped", file = &*zip.file_name().unwrap_or_default().to_string_lossy()))
}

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
        let w = &self.menu.world;
        let first = w.first && [w.questions(), "bought", "landscape", "start"].contains(&self.menu.page());
        if self.menu.asking().is_some() || first || self.menu.page() == "loading" {
            return;
        }
        let answers = in_order(q).map(|c| c.label.clone()).collect();
        let q = wusel_menu::Question { id: q.id.into(), title: q.title.clone(), text: q.text.clone(), answers, ..Default::default() };
        self.menu.ask(&mut self.ui, q);
    }

    /// An answer from the pages.
    pub(super) fn answered(&mut self, id: &str, answer: usize) {
        if id == super::release::BY_HAND {
            return self.release_starts();
        }
        if self.limits_answered(id, answer) || self.older_answered(id, answer) || self.opened_answered(id, answer) {
            return;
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
        self.other_player();
        if self.menu.world.online.service != gather::service() {
            // (with a code of another machine they have said yes to the service as well)
            self.service_changed();
        }
        if let Err(why) = done {
            self.error(&why);
        }
    }

    /// A code with which another machine gets this account.
    pub(super) fn ask_code(&mut self) {
        let (tx, rx) = channel();
        let work = move || _ = tx.send(crate::platform::get().link_code().map_err(|e| format!("{e:#}")));
        match std::thread::Builder::new().name("code".into()).spawn(work) {
            Ok(_) => {
                self.loading(tr!("menu-loading"), None, false);
                self.code = Code::Comes(rx);
            }
            Err(e) => self.error(&e.to_string()),
        }
    }

    /// One is on the screen, or was a second ago.
    pub(super) fn shows_code(&self) -> bool {
        matches!(self.code, Code::Until(..))
    }

    pub(super) fn look_code(&mut self) {
        match &mut self.code {
            Code::None => {}
            Code::Comes(rx) => {
                let Ok(come) = rx.try_recv() else { return };
                self.code = Code::None;
                self.loaded();
                match come {
                    Ok((code, good)) => {
                        self.menu.show_code(&mut self.ui, &code, good.as_secs() as u32);
                        // (a phone sleeps meanwhile, and only the time of day goes on)
                        self.code = Code::Until(SystemTime::now() + good, good.as_secs() as u32);
                    }
                    Err(why) => self.error(&why),
                }
            }
            Code::Until(end, shown) => {
                let left = end.duration_since(SystemTime::now()).map_or(0, |d| d.as_secs() as u32);
                if left != std::mem::replace(shown, left) && !self.menu.code_left(&mut self.ui, left) {
                    self.code = Code::None;
                }
            }
        }
    }

    /// Everything that is the player's is another one's now.
    pub(super) fn other_player(&mut self) {
        let w = &mut self.menu.world;
        (w.options, w.progress) = (gather::options(), super::progress());
        gather::presets(w);
        w.campaign_preset = settings::get().campaign_preset.min(2).into();
        w.online.account = gather::account();
        if let Some(p) = w.people.iter_mut().find(|p| p.seat == 0) {
            p.name = crate::platform::own_name();
        }
        self.remote_saves.clear();
        // (this reads the games with their numbers and the savegames, too)
        self.speak();
    }

    /// Something of the account page that takes a while; one at a time. `long`: with a page meanwhile.
    pub(super) fn chore(&mut self, long: bool, work: impl FnOnce() -> anyhow::Result<String> + Send + 'static) {
        if self.chore.is_some() {
            return;
        }
        if long {
            self.loading(tr!("menu-loading"), None, false);
        }
        let (tx, rx) = channel();
        let work = move || _ = tx.send(work().map_err(|e| format!("{e:#}")));
        match std::thread::Builder::new().name("account".into()).spawn(work) {
            Ok(_) => self.chore = Some(rx),
            Err(e) => self.error(&e.to_string()),
        }
    }

    pub(super) fn look_chore(&mut self) {
        let done = match self.chore.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => return,
            Some(Ok(done)) => done,
            Some(Err(TryRecvError::Disconnected)) => Ok(String::new()),
        };
        self.chore = None;
        self.loaded();
        self.menu.world.online.account = gather::account();
        self.menu.refresh(&mut self.ui);
        match done {
            Ok(text) => self.notify(&text),
            Err(why) => self.error(&why),
        }
    }

    // ---- savegames ----

    /// The page of the account shows what is true now: the answer to a new name takes a moment, and
    /// so does what another machine has switched. Whoever does not get the name is asked again.
    fn account_again(&mut self) {
        let (now, before) = (gather::account(), &self.menu.world.online.account);
        if self.menu.page() != "account" || self.signing.is_some() || now == *before {
            return;
        }
        let nameless = |a: &Option<wusel_menu::world::Account>| a.as_ref().is_some_and(|a| a.nameless.is_some());
        let refused = nameless(&now) && !nameless(before);
        self.menu.world.online.account = now;
        self.menu.refresh(&mut self.ui);
        if refused && !self.asks_name_again() {
            self.menu.ask_name(&mut self.ui);
        }
    }

    pub(crate) fn set_remote_saves(&mut self, saves: Vec<RemoteSave>) {
        self.account_again();
        if saves != self.remote_saves {
            self.remote_saves = saves;
            self.saves_changed();
        }
    }

    /// Some are written while the pages are there or were being read already ([`super::saving::keep`],
    /// and the recording of the match before): then they are read again, in a thread. True: they have come.
    pub(super) fn look_saves(&mut self) -> bool {
        let Some(come) = &self.saved else {
            let now = savegame::written();
            // (the pages over a match see to it themselves)
            if self.below.is_none() && !self.is_coming() && std::mem::replace(&mut self.written, now) != now {
                let ((to, from), remote) = (channel(), self.remote_saves.clone());
                let work = move || _ = to.send((gather::saves(&remote), gather::replays()));
                match std::thread::Builder::new().name("savegames".into()).spawn(work) {
                    Ok(_) => self.saved = Some(from),
                    Err(_) => self.saves_changed(),
                }
            }
            return false;
        };
        match come.try_recv() {
            Ok((saves, replays)) => {
                let w = &mut self.menu.world;
                (w.saves, w.replays, w.last) = (saves, replays, None);
                gather::previews(w);
                w.last = gather::last(&w.saves, w.only);
                self.saved = None;
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.saved = None;
                false
            }
        }
    }

    /// The recording of the match before is complete now.
    pub(super) fn read_again(&mut self) {
        self.written = savegame::written().wrapping_sub(1);
    }

    pub(super) fn saves_changed(&mut self) {
        // (what a thread is still reading may be older)
        (self.saved, self.written) = (None, savegame::written());
        let w = &mut self.menu.world;
        w.saves = gather::saves(&self.remote_saves);
        gather::previews(w);
        w.last = gather::last(&w.saves, w.only);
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
        assert_eq!(gather::last(&[save("a", true), save("b", false)], None).and_then(|l| l.save).as_deref(), Some("b"));
        assert_eq!(gather::last(&[save("a", true)], None), None);
    }
}
